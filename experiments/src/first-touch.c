/* SPDX-License-Identifier: 0BSD
 *
 * Experiment 508 (TODO/machine.md T-2123): the cost of the first touch of
 * a page. The program maps MIB MiB of anonymous private memory that no one
 * touched, writes one byte in each 4 KiB page, and prints the time for
 * each page in nanoseconds:
 *
 *   first-touch MIB ROUNDS
 *
 * Each round maps a new region, so each touch is a first touch. Output, one
 * line for each round, then the median:
 *
 *   round N ns_per_page X
 *   median ns_per_page X
 *
 * Exit 0 on a measurement, 1 on a failed mmap, 2 on a bad argument.
 */
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>

#define PAGE 4096UL
#define MAX_ROUNDS 31

static int cmp(const void *a, const void *b)
{
	double x = *(const double *)a, y = *(const double *)b;
	return (x > y) - (x < y);
}

int main(int argc, char **argv)
{
	if (argc != 3) {
		fprintf(stderr, "usage: first-touch MIB ROUNDS\n");
		return 2;
	}
	char *end;
	unsigned long mib = strtoul(argv[1], &end, 10);
	if (*end != '\0' || mib < 1 || mib > 65536) {
		fprintf(stderr, "first-touch: MIB is 1 to 65536, not %s\n", argv[1]);
		return 2;
	}
	unsigned long rounds = strtoul(argv[2], &end, 10);
	if (*end != '\0' || rounds < 1 || rounds > MAX_ROUNDS) {
		fprintf(stderr, "first-touch: ROUNDS is 1 to %d, not %s\n", MAX_ROUNDS, argv[2]);
		return 2;
	}
	size_t len = mib << 20;
	size_t pages = len / PAGE;
	double ns[MAX_ROUNDS];
	for (unsigned long r = 0; r < rounds; r++) {
		volatile char *p = mmap(NULL, len, PROT_READ | PROT_WRITE,
					MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		if (p == MAP_FAILED) {
			perror("first-touch: mmap");
			return 1;
		}
		struct timespec a, b;
		clock_gettime(CLOCK_MONOTONIC, &a);
		for (size_t i = 0; i < pages; i++)
			p[i * PAGE] = 1;
		clock_gettime(CLOCK_MONOTONIC, &b);
		ns[r] = ((b.tv_sec - a.tv_sec) * 1e9 + (b.tv_nsec - a.tv_nsec)) / (double)pages;
		printf("round %lu ns_per_page %.0f\n", r + 1, ns[r]);
		munmap((void *)p, len);
	}
	qsort(ns, rounds, sizeof ns[0], cmp);
	printf("median ns_per_page %.0f\n", ns[rounds / 2]);
	return 0;
}
