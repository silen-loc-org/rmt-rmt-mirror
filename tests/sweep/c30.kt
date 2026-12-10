// Calendar arithmetic without the clock: leap years, day numbers, and a Month enum with a companion lookup.
enum class Month(val days: Int) {
    JAN(31), FEB(28), MAR(31), APR(30), MAY(31), JUN(30),
    JUL(31), AUG(31), SEP(30), OCT(31), NOV(30), DEC(31);

    fun next(): Month = entries[(ordinal + 1) % entries.size]

    companion object {
        fun of(number: Int): Month {
            require(number in 1..12) { "no month $number" }
            return entries[number - 1]
        }
    }
}

data class Date(val year: Int, val month: Int, val day: Int) : Comparable<Date> {
    init {
        check(month in 1..12) { "bad month $month" }
        check(day in 1..daysIn(year, month)) { "bad day $day for $month/$year" }
    }

    override fun compareTo(other: Date): Int =
        compareValuesBy(this, other, Date::year, Date::month, Date::day)

    fun dayNumber(): Long {
        var total = 0L
        for (y in 1 until year) total += if (isLeap(y)) 366 else 365
        for (m in 1 until month) total += daysIn(year, m)
        return total + day
    }

    fun plusDays(n: Int): Date {
        var y = year
        var m = month
        var d = day + n
        while (d > daysIn(y, m)) {
            d -= daysIn(y, m)
            m++
            if (m > 12) {
                m = 1
                y++
            }
        }
        return Date(y, m, d)
    }

    override fun toString(): String = "%04d-%02d-%02d".format(year, month, day)

    companion object {
        fun isLeap(y: Int): Boolean = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0

        fun daysIn(y: Int, m: Int): Int =
            if (m == 2 && isLeap(y)) 29 else Month.of(m).days
    }
}

fun main() {
    println(Month.of(2).days)
    println(Month.DEC.next())
    println(Month.entries.filter { it.days == 30 })
    println(Month.valueOf("JUL").ordinal)
    println(runCatching { Month.of(13) }.exceptionOrNull()?.message)

    println(listOf(1900, 2000, 2023, 2024).map { Date.isLeap(it) })
    val a = Date(2024, 2, 28)
    println(a.plusDays(1))
    println(a.plusDays(2))
    println(Date(2023, 12, 31).plusDays(1))
    println(Date(2024, 1, 1).dayNumber() - Date(2023, 1, 1).dayNumber())
    println(a.dayNumber())

    val dates = listOf(Date(2025, 5, 1), Date(2024, 12, 9), Date(2025, 1, 15))
    println(dates.sorted().map { it.toString() })
    println(dates.max())
    println(dates.minWithOrNull(compareBy { it.dayNumber() }))
    println(runCatching { Date(2023, 2, 29) }.exceptionOrNull()?.message)
    println(Date(2000, 2, 29))
    val spans = dates.sorted().zipWithNext { x, y -> y.dayNumber() - x.dayNumber() }
    println(spans)
    println(Date.daysIn(1900, 2) + Date.daysIn(2400, 2))
    println(Month.entries.sumOf { it.days })
    println(Month.entries.take(3).joinToString { it.name.lowercase().replaceFirstChar { c -> c.uppercase() } })
}
