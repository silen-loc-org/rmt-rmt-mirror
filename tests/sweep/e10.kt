// A rule engine: a fun interface Rule, a class with a lazily built index, the contains and invoke
// operators, a sealed Verdict with when, Set and Map from the rules' names, and a reduce over rules.
fun interface Rule {
    fun check(order: Order): Verdict?
}

sealed class Verdict(val code: String) {
    class Allow(code: String) : Verdict(code)
    class Deny(code: String, val reason: String) : Verdict(code)
}

data class Order(val id: Int, val amount: Int, val country: String, val tags: Set<String> = emptySet())

class RuleSet(private val rules: LinkedHashMap<String, Rule>) {
    constructor(vararg pairs: Pair<String, Rule>) : this(linkedMapOf(*pairs))

    val names: List<String> get() = rules.keys.toList()

    private val index: Map<String, Int> by lazy {
        println("building index")
        rules.keys.withIndex().associate { (i, k) -> k to i }
    }

    operator fun contains(name: String): Boolean = name in rules

    operator fun invoke(order: Order): List<Verdict> =
        rules.values.mapNotNull { it.check(order) }

    fun position(name: String): Int? = index[name]

    fun with(name: String, rule: Rule): RuleSet {
        val next = LinkedHashMap(rules)
        next[name] = rule
        return RuleSet(next)
    }
}

fun describe(v: Verdict): String = when (v) {
    is Verdict.Allow -> "allow(${v.code})"
    is Verdict.Deny -> "deny(${v.code}: ${v.reason})"
}

val maxAmount = Rule { o -> if (o.amount > 1000) Verdict.Deny("max", "over ${o.amount}") else null }

val sanctioned = setOf("XX", "YY")

val countryRule = Rule { o ->
    when {
        o.country in sanctioned -> Verdict.Deny("geo", o.country)
        o.country == "US" -> Verdict.Allow("domestic")
        else -> null
    }
}

val tagRule = Rule { o -> if ("fraud" in o.tags) Verdict.Deny("tag", "flagged") else null }

fun main() {
    val base = RuleSet("max" to maxAmount, "geo" to countryRule, "tag" to tagRule)
    println(base.names)
    println("geo" in base)
    println("nope" in base)
    val orders = listOf(
        Order(1, 50, "US"),
        Order(2, 2000, "DE"),
        Order(3, 10, "XX", setOf("gift")),
        Order(4, 700, "FR", setOf("fraud")),
        Order(5, 1500, "US"),
    )
    for (o in orders) {
        val verdicts = base(o)
        println("order ${o.id}: ${verdicts.map { describe(it) }}")
    }
    println(base.position("tag"))
    println(base.position("max"))
    println(base.position("zzz"))
    val extended = base.with("big") { o -> if (o.tags.size > 1) Verdict.Allow("multi") else null }
    println(extended.names)
    println(extended(Order(6, 5, "US", setOf("a", "b"))).map { describe(it) })
    println(base(Order(7, 5, "US", setOf("a", "b"))).size)
    val denied = orders.count { o -> base(o).any { it is Verdict.Deny } }
    println("denied=$denied")
    val codes = orders.flatMap { base(it) }.map { it.code }.toSortedSet()
    println(codes)
    val reasons = orders.flatMap { base(it) }.filterIsInstance<Verdict.Deny>().associate { it.code to it.reason }
    println(reasons)
}
