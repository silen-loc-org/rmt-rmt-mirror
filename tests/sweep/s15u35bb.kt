// The synthetic constructor with defaults marks its `this(..)` call again after an inline default's expansion.
class Tag(val name: String, private val attrs: MutableMap<String, String> = linkedMapOf(), val depth: Int = 3) {
    val label = name + attrs.size + depth
}

class Pair2(val a: Int, val rest: List<Int> = listOf(a)) {
    val total = a + rest.size
}

fun main() {
    println(Tag("a").label)
    println(Tag("b", mutableMapOf("k" to "v")).label)
    println(Pair2(4).total)
}
