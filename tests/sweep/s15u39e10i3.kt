// Loops over value classes of the module as keys, values, elements of Java collections and destructured entries.
@JvmInline
value class Key(val s: String)

@JvmInline
value class Num(val n: Int)

@JvmInline
value class Big(val n: Long)

fun keysOf(m: LinkedHashMap<Key, Int>) {
    for (k in m.keys) println(k.s)
}

fun valuesOf(m: Map<String, Num>) {
    for (v in m.values) println(v.n)
}

fun destr(m: Map<Key, Big>) {
    for ((k, v) in m) println(k.s + v.n)
}

fun destrNum(m: Map<String, Num>) {
    for ((k, v) in m) println(k + v.n)
}

fun listOfKeys(l: List<Key>) {
    for (x in l) println(x.s)
}

fun hashSetOfKeys(s: HashSet<Key>) {
    for (x in s) println(x.s)
}

fun hashSetPrint(s: HashSet<Key>) {
    for (x in s) println(x)
}

fun arrayListPrint(l: ArrayList<Key>) {
    for (x in l) println(x)
}

fun nullableKeys(l: List<Key?>) {
    for (x in l) println(x)
}

fun setOfNums(s: Set<Num>) {
    for (x in s) println(x.n)
}

fun main() {
    val m = LinkedHashMap<Key, Int>()
    m[Key("a")] = 1
    m[Key("b")] = 2
    keysOf(m)
    valuesOf(mapOf("x" to Num(3)))
    val b = LinkedHashMap<Key, Big>()
    b[Key("c")] = Big(5L)
    destr(b)
    destrNum(mapOf("y" to Num(4)))
    listOfKeys(listOf(Key("q")))
    hashSetOfKeys(hashSetOf(Key("h")))
    hashSetPrint(hashSetOf(Key("p")))
    arrayListPrint(arrayListOf(Key("r")))
    nullableKeys(listOf(Key("n"), null))
    setOfNums(setOf(Num(7)))
}
