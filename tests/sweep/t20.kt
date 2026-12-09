fun main() { val x: Long = 1_000_000_007; var acc = 1L; repeat(20) { acc = acc * 31 % x }; println(acc) }
