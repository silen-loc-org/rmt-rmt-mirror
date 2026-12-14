@JvmInline
value class Sku(val code: String) {
    fun isHeavy(): Boolean = code.length > 4
}

@JvmInline
value class Pct(val value: Int)

@JvmInline
value class Rank(val level: Int)

class Catalog {
    private val discounts = HashMap<Sku, Pct>()

    fun find(name: String): Sku? = if (name == "apple") Sku("apple") else null

    fun discount(sku: Sku?): Pct = if (sku == null) Pct(0) else discounts[sku] ?: Pct(5)

    fun setDiscount(sku: Sku, p: Pct) {
        discounts[sku] = p
    }
}

fun codeOrEmpty(s: Sku?): String = if (s == null) "" else s.code

fun cmpTop(a: Rank, b: Rank): Int = a.level.compareTo(b.level)

fun find(name: String): Sku? = if (name == "apple") Sku("apple") else null

fun main() {
    val cat = Catalog()
    println(cat.find("ghost")?.isHeavy())
    println(cat.find("apple")?.isHeavy())
    println(cat.discount(null))
    cat.setDiscount(Sku("kiwi"), Pct(15))
    println(cat.discount(Sku("kiwi")))
    println(cat.discount(cat.find("ghost")).value)
    println(find("ghost")?.isHeavy())

    val candidates: List<Sku?> = listOf(null, Sku("x"), null, Sku("yyyyy"))
    println(candidates.map { codeOrEmpty(it) })
    for (c in candidates) println(codeOrEmpty(c))
    println(cmpTop(Rank(1), Rank(2)))
}
