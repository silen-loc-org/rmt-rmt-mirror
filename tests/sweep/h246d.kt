@JvmInline
value class UserId(val raw: Int)

@JvmInline
value class Email(val text: String) {
    val domain: String get() = text.substringAfter('@', "")
}

@JvmInline
value class Celsius(val degrees: Double) {
    operator fun plus(other: Celsius): Celsius = Celsius(degrees + other.degrees)

    fun toF(): Double = degrees * 9 / 5 + 32
}

class Registry {
    private val byId = HashMap<UserId, Email>()
    private val seen = mutableSetOf<UserId>()

    fun register(id: UserId, email: Email): Boolean {
        seen.add(id)
        return byId.put(id, email) == null
    }

    fun lookup(id: UserId): Email? = byId[id]

    fun domains(): List<String> = byId.values.map { it.domain }.sorted()

    fun ids(): Set<UserId> = seen
}

fun pick(ids: List<UserId>, pivot: UserId): List<UserId> = ids.filter { it.raw > pivot.raw }

fun describe(e: Email?): String = when (e) {
    null -> "none"
    else -> "mail to ${e.domain}"
}

fun main() {
    val reg = Registry()
    println(reg.register(UserId(1), Email("ann@a.org")))
    println(reg.register(UserId(2), Email("bob@b.com")))
    println(reg.register(UserId(1), Email("ann@c.net")))
    println(reg.lookup(UserId(1))?.text)
    println(reg.lookup(UserId(9)))
    println(reg.domains())
    println(reg.ids().map { it.raw }.sorted())
    println(describe(reg.lookup(UserId(2))))
    println(describe(reg.lookup(UserId(3))))

    val ids = listOf(UserId(5), UserId(1), UserId(8))
    println(pick(ids, UserId(4)))
    println(ids.contains(UserId(8)))
    println(ids.indexOf(UserId(1)))
    println(ids.map { it.raw * 2 })
    println(UserId(7) == UserId(7))
    println(UserId(7).equals(7))

    val temps = listOf(Celsius(10.0), Celsius(-4.5), Celsius(37.0))
    val total = temps.fold(Celsius(0.0)) { acc, t -> acc + t }
    println(total.degrees)
    println(temps.map { it.toF() })
    println(temps.maxBy { it.degrees }.degrees)
    val tempIndex = temps.associateBy { it.degrees > 0 }
    println(tempIndex.keys)

    val byEmail: Map<Email, Int> = mapOf(Email("x@y.z") to 1, Email("q@r.s") to 2)
    println(byEmail[Email("q@r.s")])
    println(byEmail.keys.map { it.domain })

    val counts = HashMap<UserId, Int>()
    for (i in listOf(1, 2, 1, 3, 1, 2)) {
        counts[UserId(i)] = (counts[UserId(i)] ?: 0) + 1
    }
    println(counts.entries.sortedBy { it.key.raw }.map { "${it.key.raw}:${it.value}" })

    val nullable: UserId? = null
    println(nullable?.raw ?: -1)
    val boxed: Any = UserId(42)
    println(boxed is UserId)
    println((boxed as UserId).raw + 1)
    val arr = arrayOf(UserId(3), UserId(4))
    println(arr.sumOf { it.raw })
    println(Email("no-at").domain.isEmpty())
}
