// Nullable value classes: Sku? in lists and maps, elvis fallbacks and safe calls.
@JvmInline
value class Sku(val code: String) {
    fun isHeavy(): Boolean = code.length > 4
}

@JvmInline
value class Pct(val value: Int)

class Catalog {
    private val items = LinkedHashMap<String, Sku>()
    private val discounts = HashMap<Sku, Pct>()

    fun add(name: String, sku: Sku?): Boolean {
        if (sku == null) return false
        items[name] = sku
        return true
    }

    fun find(name: String): Sku? = items[name]

    fun discount(sku: Sku?): Pct = if (sku == null) Pct(0) else discounts[sku] ?: Pct(5)

    fun setDiscount(sku: Sku, p: Pct) {
        discounts[sku] = p
    }
}

fun <T> firstPresent(xs: List<T?>): T? {
    for (x in xs) if (x != null) return x
    return null
}

fun codeOrEmpty(s: Sku?): String = s?.code ?: ""

fun main() {
    val cat = Catalog()
    println(cat.add("apple", Sku("apple")))
    println(cat.add("ghost", null))
    println(cat.add("kiwi", Sku("kiwi")))
    println(cat.find("apple"))
    println(cat.find("ghost"))
    println(cat.find("kiwi")?.isHeavy())
    println(cat.find("apple")?.isHeavy())
    println(cat.discount(null))
    println(cat.discount(Sku("kiwi")))
    cat.setDiscount(Sku("kiwi"), Pct(15))
    println(cat.discount(Sku("kiwi")))
    println(cat.discount(cat.find("ghost")).value)

    val candidates: List<Sku?> = listOf(null, Sku("x"), null, Sku("yyyyy"))
    println(candidates)
    println(candidates.filterNotNull())
    println(candidates.map { codeOrEmpty(it) })
    println(firstPresent(candidates))
    println(firstPresent<Sku>(listOf(null)))
    println(candidates.count { it?.isHeavy() == true })
    println(candidates.map { it?.code?.length })
    println(candidates.mapNotNull { it?.code })
    val heavy: Sku? = candidates.lastOrNull()
    println(heavy ?: Sku("fallback"))
    println((heavy ?: Sku("fallback")).code)
    val nothing: Sku? = null
    println(nothing ?: "none")
    println(nothing?.code ?: "no code")
    println(nothing.let { it == null })

    val byName: Map<String, Sku?> = mapOf("a" to Sku("a1"), "b" to null)
    println(byName)
    println(byName["a"])
    println(byName["b"])
    println(byName["zz"])
    println(byName.values.filterNotNull().map { it.code })
    val pctMap = mapOf(Sku("q") to Pct(3))
    println(pctMap[Sku("q")]?.value)
    println(pctMap[Sku("r")]?.value ?: -1)
    val pairs: List<Pair<Sku?, Pct?>> = listOf(Sku("p") to null, null to Pct(2))
    println(pairs)
    println(pairs.map { (s, p) -> (s?.code ?: "-") + ":" + (p?.value ?: 0) })
    val sizes: MutableList<Pct?> = mutableListOf()
    sizes.add(Pct(1))
    sizes.add(null)
    println(sizes)
    println(sizes.sumOf { it?.value ?: 0 })
    println(Sku("z") == Sku("z"))
}
