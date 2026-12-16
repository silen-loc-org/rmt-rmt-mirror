data class Date(val year: Int, val month: Int, val day: Int) {
    init {
        check(month in 1..12) { "bad month $month" }
        check(day in 1..31) { "bad day $day" }
    }
}

fun main() {
    println(Date(2024, 2, 3))
}
