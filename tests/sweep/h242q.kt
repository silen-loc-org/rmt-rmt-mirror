@JvmInline
value class Meters(val value: Double) {
    operator fun plus(other: Meters): Meters = Meters(value + other.value)
    operator fun times(k: Int): Meters = Meters(value * k)
    val feet: Double
        get() = value * 3.28084
    override fun toString(): String = "${value}m"
}

@JvmInline
value class UserId(val raw: Int) {
    init {
        require(raw > 0) { "id must be positive: $raw" }
    }
}

@JvmInline
value class Name(private val s: String) {
    val initial: Char
        get() = s.first()

    fun shout(): String = s.uppercase() + "!"
}

fun lookup(ids: Map<UserId, Name>, id: UserId): String = ids[id]?.shout() ?: "nobody"

fun totalLength(route: List<Meters>): Meters = route.fold(Meters(0.0)) { acc, m -> acc + m }

fun describe(any: Any): String = when (any) {
    is Meters -> "meters ${any.value}"
    is UserId -> "user ${any.raw}"
    is Name -> "name ${any.initial}"
    else -> "other"
}

fun maybeId(raw: Int?): UserId? = raw?.takeIf { it > 0 }?.let { UserId(it) }

class Inventory(private val slots: MutableList<Meters> = mutableListOf()) {
    fun add(m: Meters): Inventory {
        slots += m
        return this
    }

    fun longest(): Meters? = slots.maxByOrNull { it.value }
}

fun main() {
    val a = Meters(1.5)
    val b = Meters(2.0)
    println(a + b)
    println(b * 3)
    println(totalLength(listOf(a, b, Meters(0.25))))
    println("feet: %.2f".format((a + b).feet))

    val users = mapOf(UserId(7) to Name("ann"), UserId(9) to Name("bo"))
    println(lookup(users, UserId(7)))
    println(lookup(users, UserId(8)))

    val bad = runCatching { UserId(0) }
    println(bad.exceptionOrNull()?.message)

    println(maybeId(null))
    println(maybeId(-3))
    println(maybeId(12)?.raw)

    val any: Any = Meters(4.0)
    println(any is Meters)
    println(describe(any))
    println(describe(UserId(3)))
    println(describe(Name("cy")))
    println(describe("plain"))

    val inv = Inventory().add(a).add(b).add(Meters(0.5))
    println(inv.longest())
    println(Inventory().longest())
    println(Name("zed").initial)
    println(Name("zed").shout())
}
