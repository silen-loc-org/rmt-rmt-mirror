// Generic calls whose type variable gets lower bounds from several arguments of different types (row 15r44a1a7a3c):
// `mapOf("a" to 1, "b" to "x")` infers `V` as the common supertype of `Int` and `String` (erased to `Object`), not the
// first value's type, so the read of `"b"` is not cast to `Integer`. Derived from kotlinc output (the `Signature` of
// `mapOf`'s `Map<String, Object>` and the read without a `checkcast`).

fun mixed() {
    val m = mapOf("a" to 1, "b" to "x")
    val v = m["b"]
    println(v)
}

fun mutableMixed() {
    val m = mutableMapOf("a" to 1, "b" to "x")
    println(m["b"])
}

fun hashed() {
    val m = hashMapOf("a" to 1, "b" to "x")
    println(m["b"])
}

fun loop() {
    val m = mapOf("a" to 1, "b" to "x")
    for ((k, v) in m) println("$k=$v")
}

fun firstValue() {
    val m = mapOf("a" to 1, "b" to "x")
    println(m.values.first())
}

fun set() {
    val s = setOf(1, "a")
    println(s.first())
    println(s.elementAt(1))
}

fun nested() {
    val l = listOf(listOf(1), listOf("a"))
    println(l[1][0])
}

fun <T> pick(a: T, b: T): T = a

fun picked() {
    val v = pick(1, "x")
    println(v)
}

fun pairs() {
    val l = listOf(Pair("a", 1), Pair("b", "x"))
    println(l[1].second)
}

fun elements() {
    val l = listOf(1, "two", 3.0)
    println(l[1])
}

// The first pair's key is an `Int` and the second pair's value an `Int`: `V` takes `String` and `Int`, and an `is`
// check on the read is not folded to the first value's type.
fun mixedKeys() {
    val m = mapOf(1 to "a", "b" to 2)
    val v = m["b"]
    println(if (v is String) "str" else "other")
    println(v)
}

fun pairsOfMixed() {
    val l = listOf(1 to "a", 2 to 3)
    println(l[1].second)
}

fun main() {
    mixed()
    mutableMixed()
    hashed()
    loop()
    firstValue()
    set()
    nested()
    picked()
    pairs()
    elements()
    mixedKeys()
    pairsOfMixed()
}
