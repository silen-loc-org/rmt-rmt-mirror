@JvmInline
value class Pct(val value: Int)

@JvmInline
value class Sku(val code: String)

fun main() {
    val sizes: MutableList<Pct?> = mutableListOf()
    sizes.add(Pct(1))
    sizes.add(null)
    println(sizes)
    println(sizes.sumOf { it?.value ?: 0 })
    val names = mutableListOf<Sku?>()
    names.add(Sku("a"))
    println(names)
    val mixed = mutableListOf(Sku("b"), null)
    println(mixed.size)
}
