// Time arithmetic on minutes: companion constants, a wrapper with operators, and a formatted schedule.
class Minutes private constructor(val total: Int) : Comparable<Minutes> {
    operator fun plus(o: Minutes): Minutes = of(total + o.total)

    operator fun minus(o: Minutes): Minutes = of(total - o.total)

    operator fun times(k: Int): Minutes = of(total * k)

    override fun compareTo(other: Minutes): Int = total.compareTo(other.total)

    override fun toString(): String {
        val h = total / 60
        val m = total % 60
        return "%02d:%02d".format(h, m)
    }

    companion object {
        const val DAY = 24 * 60

        fun of(raw: Int): Minutes = Minutes(((raw % DAY) + DAY) % DAY)

        fun parse(s: String): Minutes? {
            val (h, m) = s.split(":").map { it.toIntOrNull() ?: return null }
            if (h !in 0..23 || m !in 0..59) return null
            return of(h * 60 + m)
        }
    }
}

data class Trip(val code: String, val depart: Minutes, val duration: Int)

object Schedule {
    private val trips = mutableListOf<Trip>()
    lateinit var carrier: String

    fun add(t: Trip) {
        trips.add(t)
    }

    fun arrivals(): List<Pair<String, Minutes>> = trips.map { it.code to it.depart + Minutes.of(it.duration) }

    fun busiest(window: IntRange): String? {
        val counts = trips.groupingBy { it.depart.total / 60 }.eachCount()
        return counts.filterKeys { it in window }.maxByOrNull { it.value }?.let { "hour ${it.key}" }
    }
}

fun period(m: Minutes): String = when (m.total) {
    in 0 until 6 * 60 -> "night"
    in 6 * 60 until 12 * 60 -> "morning"
    in 12 * 60 until 18 * 60 -> "afternoon"
    else -> "evening"
}

fun main() {
    Schedule.carrier = "rail"
    val times = listOf("07:30", "13:05", "23:50", "25:00", "x:10")
    val parsed = times.map { Minutes.parse(it) }
    println(parsed)
    val a = Minutes.parse("07:30")!!
    val b = Minutes.parse("13:05")!!
    println(b - a)
    println(a - b)
    println(a * 3)
    println(a < b)
    println(listOf(b, a).sorted())
    Schedule.add(Trip("T1", a, 95))
    Schedule.add(Trip("T2", b, 240))
    Schedule.add(Trip("T3", Minutes.parse("13:40")!!, 30))
    for ((code, arr) in Schedule.arrivals()) println("$code arrives $arr (${period(arr)})")
    println(Schedule.busiest(0..23))
    println(Schedule.busiest(0..5))
    println(Schedule.carrier)
    println(Minutes.DAY)
    println(period(Minutes.of(-30)))
}
