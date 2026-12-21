enum class Weekday { MON, TUE, WED, THU, FRI, SAT, SUN;
    fun isWeekend(): Boolean = this == SAT || this == SUN
}

fun isLeap(y: Int): Boolean = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0

fun daysInMonth(y: Int, m: Int): Int = when (m) {
    2 -> if (isLeap(y)) 29 else 28
    4, 6, 9, 11 -> 30
    in 1..12 -> 31
    else -> throw IllegalArgumentException("month $m")
}

// Zeller-like congruence: 0 = Saturday in the formula, mapped to Weekday
fun weekday(y0: Int, m0: Int, d: Int): Weekday {
    var y = y0
    var m = m0
    if (m < 3) {
        m += 12
        y -= 1
    }
    val k = y % 100
    val j = y / 100
    val h = (d + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j) % 7
    val table = arrayOf(Weekday.SAT, Weekday.SUN, Weekday.MON, Weekday.TUE, Weekday.WED, Weekday.THU, Weekday.FRI)
    return table[h]
}

data class Date(val year: Int, val month: Int, val day: Int) : Comparable<Date> {
    init {
        require(month in 1..12) { "bad month $month" }
        require(day in 1..daysInMonth(year, month)) { "bad day $day for $year-$month" }
    }

    fun plusDays(n: Int): Date {
        var y = year
        var m = month
        var d = day + n
        while (d > daysInMonth(y, m)) {
            d -= daysInMonth(y, m)
            m++
            if (m > 12) {
                m = 1
                y++
            }
        }
        return Date(y, m, d)
    }

    fun ordinal(): Int {
        var total = 0
        for (yy in 1 until year) total += if (isLeap(yy)) 366 else 365
        for (mm in 1 until month) total += daysInMonth(year, mm)
        return total + day
    }

    override fun compareTo(other: Date): Int = compareValuesBy(this, other, { it.year }, { it.month }, { it.day })

    override fun toString(): String = "%04d-%02d-%02d".format(year, month, day)
}

fun daysBetween(a: Date, b: Date): Int = b.ordinal() - a.ordinal()

fun main() {
    println((1900..2001).filter { isLeap(it) }.size)
    println(listOf(1900, 2000, 2024, 2100).map { isLeap(it) })
    println(daysInMonth(2024, 2) + daysInMonth(2023, 2))
    val start = Date(2024, 2, 27)
    for (n in listOf(1, 2, 3, 30, 366)) {
        val d = start.plusDays(n)
        println("$start + $n = $d ${weekday(d.year, d.month, d.day)}")
    }
    println(daysBetween(Date(2000, 1, 1), Date(2024, 12, 31)))
    println(weekday(2026, 12, 21))
    println(weekday(2000, 1, 1))
    val dates = listOf(Date(2025, 5, 1), Date(2024, 12, 31), Date(2025, 1, 15))
    println(dates.sorted())
    println(dates.maxOrNull())
    val weekends = (0 until 14).map { start.plusDays(it) }
        .filter { weekday(it.year, it.month, it.day).isWeekend() }
    println(weekends.map { it.day })
    println(Weekday.entries.filter { !it.isWeekend() }.joinToString { it.name.lowercase() })
    try {
        Date(2023, 2, 29)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(Date(2024, 1, 31).plusDays(1))
    println(Date(2024, 12, 31).plusDays(1) == Date(2025, 1, 1))
    val months = (1..12).map { daysInMonth(2025, it) }
    println(months.sum() to months.count { it == 30 })
}
