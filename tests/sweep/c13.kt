// Interfaces with properties and defaults, object expressions implementing two interfaces, and interface delegation.
interface Clock {
    val now: Int
    fun tick(): Int
}

interface Logger {
    val lines: MutableList<String>
    fun log(msg: String) {
        lines.add("[${prefix()}] $msg")
    }

    fun prefix(): String = "log"
}

class Counter(override val now: Int = 0) : Clock {
    override fun tick(): Int = now + 1
}

class Service(private val clock: Clock) : Logger {
    override val lines: MutableList<String> = mutableListOf()
    private var calls = 0

    override fun prefix(): String = "svc${clock.now}"

    fun handle(req: String): String {
        calls++
        log("handle $req #$calls")
        return req.reversed()
    }
}

class Stamped(private val base: Clock) : Clock by base {
    override fun tick(): Int = base.tick() * 10
}

fun makeClockAndLog(start: Int): Pair<Clock, Logger> {
    var ticks = start
    val clock = object : Clock, Comparable<Clock> {
        override val now: Int get() = ticks
        override fun tick(): Int {
            ticks += 1
            return ticks
        }

        override fun compareTo(other: Clock): Int = now.compareTo(other.now)
    }
    val logger = object : Logger, Iterable<String> {
        override val lines: MutableList<String> = ArrayList()
        override fun prefix(): String = "anon"
        override fun iterator(): Iterator<String> = lines.iterator()
    }
    return clock to logger
}

fun main() {
    val svc = Service(Counter(4))
    println(svc.handle("abc"))
    println(svc.handle("xy"))
    svc.lines.forEach(::println)

    val stamped = Stamped(Counter(7))
    println("now=${stamped.now} tick=${stamped.tick()}")
    println(stamped.tick() + stamped.now)

    val (clock, logger) = makeClockAndLog(20)
    println(clock.tick())
    println(clock.tick())
    println(clock.now)
    if (logger is Logger) {
        logger.log("first")
        logger.log("second")
    }
    val lines = (logger as Iterable<String>).toList()
    println(lines.size)
    println(logger.lines)
    println(logger.prefix())

    val other = object : Clock {
        override val now: Int = 99
        override fun tick(): Int = now
    }
    println(other.tick() - clock.now)
    println(clock is Comparable<*>)
    println((clock as Comparable<Clock>).compareTo(other))

    val clocks: List<Clock> = listOf(Counter(1), stamped, other)
    println(clocks.map { it.now })
    println(clocks.sumOf { it.tick() })
    println(clocks.maxByOrNull { it.now }?.now)
}
