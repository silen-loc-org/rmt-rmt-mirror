data class Date(val y: Int, val m: Int, val d: Int) : Comparable<Date> {
    override fun compareTo(other: Date): Int = compareValuesBy(this, other, Date::y, Date::m, Date::d)

    fun isLeap(): Boolean = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0

    fun daysInMonth(): Int = when (m) {
        2 -> if (isLeap()) 29 else 28
        4, 6, 9, 11 -> 30
        else -> 31
    }

    fun next(): Date = when {
        d < daysInMonth() -> copy(d = d + 1)
        m < 12 -> Date(y, m + 1, 1)
        else -> Date(y + 1, 1, 1)
    }

    // Julian day number (proleptic Gregorian).
    fun ordinal(): Long {
        val a = (14 - m) / 12
        val yy = (y + 4800 - a).toLong()
        val mm = (m + 12 * a - 3).toLong()
        return d + (153 * mm + 2) / 5 + 365 * yy + yy / 4 - yy / 100 + yy / 400 - 32045
    }

    // JDN 0 is a Monday.
    fun weekday(): String = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")[(ordinal() % 7).toInt()]

    override fun toString(): String = "%04d-%02d-%02d".format(y, m, d)
}

fun parseDate(s: String): Date {
    val parts = s.split("-")
    return Date(Integer.parseInt(parts[0]), Integer.parseInt(parts[1]), Integer.parseInt(parts[2]))
}

fun daysBetween(a: Date, b: Date): Long = b.ordinal() - a.ordinal()

fun addDays(start: Date, n: Int): Date {
    var cur = start
    repeat(n) { cur = cur.next() }
    return cur
}

fun main() {
    val leap = parseDate("2028-02-28")
    println("${leap} next=${leap.next()} next2=${leap.next().next()}")
    println("century: ${Date(1900, 2, 28).next()} ${Date(2000, 2, 28).next()}")
    val years = (1896..1912).filter { Date(it, 2, 1).isLeap() }
    println("leap years: $years")

    val launch = parseDate("2026-12-21")
    val target = parseDate("2027-03-01")
    println("days: ${daysBetween(launch, target)}")
    println("weekday: ${launch.weekday()} ${target.weekday()} ${parseDate("2000-01-01").weekday()}")
    println("plus 100: ${addDays(launch, 100)}")

    val dates = listOf(parseDate("2025-07-04"), parseDate("2024-12-31"), parseDate("2025-01-15"))
    println(dates.sorted())
    println(dates.max())

    println(Integer.parseInt("-17") + Integer.parseInt("ff", 16))
    println("12x".toIntOrNull() ?: "not a number")
    println(Integer.toBinaryString(10) + " " + Integer.bitCount(255) + " " + Integer.toHexString(48879))
    println(Character.isDigit('৩') || Character.isDigit('5'))
    println("%02d:%02d".format(90 / 60, 90 % 60))
}
