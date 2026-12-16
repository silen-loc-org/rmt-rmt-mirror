data class Stamp(val year: Int, val month: Int, val day: Int) {
    init {
        check(month in 1..12) { "bad month $month" }
        check(day in 1..31) { "bad day $day for $month/$year" }
    }
}

fun pick(n: Int, big: Long): String {
    require(n in 0..9) { "digit $n" }
    require(big.toLong() in 0L..99L) { "big $big" }
    return "ok $n $big"
}

fun main() {
    println(Stamp(2024, 2, 3))
    println(runCatching { Stamp(2024, 13, 3) }.exceptionOrNull()?.message)
    println(runCatching { Stamp(2024, 2, 40) }.exceptionOrNull()?.message)
    println(pick(4, 50L))
    println(runCatching { pick(12, 5L) }.exceptionOrNull()?.message)
}
