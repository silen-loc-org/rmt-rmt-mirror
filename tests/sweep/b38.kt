// Nullable chains: safe calls on maps and nested objects, elvis with throw, let, and null-aware folding.
data class Address(val city: String?, val zip: String?)

data class Customer(val name: String, val address: Address?, val tags: List<String>?)

class Directory(private val byId: Map<Int, Customer?>) {
    fun find(id: Int): Customer? = byId[id]

    fun cityOf(id: Int): String? = find(id)?.address?.city

    fun zipPrefix(id: Int): String = find(id)?.address?.zip?.take(3) ?: "000"

    fun firstTag(id: Int): String? = find(id)?.tags?.firstOrNull()

    fun requireCity(id: Int): String =
        cityOf(id) ?: throw IllegalArgumentException("no city for $id")
}

fun lengthOrNull(s: String?): Int? = s?.length

fun combine(a: String?, b: String?): String = when {
    a != null && b != null -> "$a+$b"
    a != null -> a
    b != null -> b
    else -> "none"
}

fun main() {
    val dir = Directory(
        mapOf(
            1 to Customer("ann", Address("Lyon", "69001"), listOf("vip", "eu")),
            2 to Customer("ben", Address(null, "10001"), null),
            3 to Customer("cy", null, listOf()),
            4 to null
        )
    )
    for (id in 1..5) {
        println("$id city=${dir.cityOf(id)} zip=${dir.zipPrefix(id)} tag=${dir.firstTag(id)}")
    }
    println(dir.requireCity(1))
    println(runCatching { dir.requireCity(2) }.exceptionOrNull()?.message)

    println(dir.find(3)?.tags?.size ?: -1)
    println(dir.find(2)?.tags?.size ?: -1)
    println(lengthOrNull(dir.cityOf(1)))
    println(lengthOrNull(dir.cityOf(9)))

    println(combine(null, null))
    println(combine("a", null))
    println(combine(null, "b"))
    println(combine("a", "b"))

    val name = dir.find(1)?.name?.let { it.replaceFirstChar { c -> c.uppercaseChar() } }
    println(name)
    val upper = dir.find(9)?.name?.uppercase() ?: "anonymous"
    println(upper)

    val tagCount = listOf(1, 2, 3, 4).sumOf { id -> dir.find(id)?.tags?.size ?: 0 }
    println("tags=$tagCount")

    val zips = (1..4).mapNotNull { dir.find(it)?.address?.zip }
    println(zips)

    var last: String? = null
    for (id in 1..4) last = dir.cityOf(id) ?: last
    println(last)

    val cityLength = dir.find(1)?.address?.city?.length ?: 0
    println(cityLength)
    val nonNullTags = dir.find(1)?.tags!!
    println(nonNullTags.joinToString("/"))
    println(dir.find(2)?.address?.zip?.toIntOrNull()?.plus(1))
}
