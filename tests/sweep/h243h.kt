class Profile(
    val name: String?,
    val address: Address?,
    val tags: List<String>?
)

class Address(val city: String?, val zip: String?)

fun cityOf(p: Profile?): String = p?.address?.city ?: "unknown"

fun zipLength(p: Profile?): Int = p?.address?.zip?.length ?: 0

fun firstTag(p: Profile?): String? = p?.tags?.firstOrNull()?.takeIf { it.isNotBlank() }

fun shout(s: String?): String? = s?.uppercase()?.let { "$it!" }

fun parseAge(s: String?): Int? = s?.trim()?.toIntOrNull()?.takeIf { it in 0..150 }

fun lengthOrThrow(s: String?): Int = s?.length ?: throw IllegalArgumentException("null input")

class Node(val value: Int, var next: Node? = null)

fun lastValue(head: Node?): Int? {
    var cur = head ?: return null
    while (true) {
        cur = cur.next ?: return cur.value
    }
}

fun sumOfValues(head: Node?): Int {
    var total = 0
    var cur: Node? = head
    while (cur != null) {
        total += cur.value
        cur = cur.next
    }
    return total
}

fun main() {
    val full = Profile("ann", Address("Oslo", "0150"), listOf(" ", "vip"))
    val partial = Profile(null, Address(null, null), emptyList())
    val none: Profile? = null
    println(cityOf(full) + " " + cityOf(partial) + " " + cityOf(none))
    println(zipLength(full) + zipLength(partial) + zipLength(none))
    println(firstTag(full))
    println(firstTag(partial))
    println(firstTag(Profile("x", null, listOf("", "t"))))
    println(full.name?.length ?: -1)
    println(partial.name?.length ?: -1)

    println(shout("hey"))
    println(shout(null))
    println(parseAge(" 42 "))
    println(parseAge("200"))
    println(parseAge("abc"))
    println(parseAge(null))
    println(listOf("7", "x", "150").mapNotNull { parseAge(it) })

    try {
        println(lengthOrThrow("four"))
        println(lengthOrThrow(null))
    } catch (e: IllegalArgumentException) {
        println("threw: ${e.message}")
    }

    val list = Node(1, Node(2, Node(3)))
    println(lastValue(list))
    println(lastValue(null))
    println(sumOfValues(list))

    val maybe: String? = if (full.name!!.isNotEmpty()) full.name else null
    println(maybe?.length)

    var counter: Int? = null
    counter = (counter ?: 0) + 5
    counter = counter?.times(3)
    println(counter)

    val nested: Map<String, Map<String, Int>?> = mapOf("a" to mapOf("x" to 1), "b" to null)
    println(nested["a"]?.get("x"))
    println(nested["b"]?.get("x"))
    println(nested["c"]?.get("x") ?: "absent")

    val names: List<String?> = listOf("Zoe", null, "Al")
    val lens = names.map { it?.length }
    println(lens)
    println(names.filterNotNull().sorted())
    println(names.firstOrNull { it == null } == null)

    val safe = full.tags?.let { ts -> ts.size * 10 } ?: 0
    println(safe)
    val chained: Int? = full.address?.zip?.toIntOrNull()
    println(chained)
    println(null?.hashCode())
    println((null as String?) ?: "fallback")
}
