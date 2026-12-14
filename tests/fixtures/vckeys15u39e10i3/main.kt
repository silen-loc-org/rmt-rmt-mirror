@JvmInline
value class Key(val s: String)

@JvmInline
value class Num(val n: Int)

@JvmInline
value class Big(val n: Long)

fun keysOf(m: LinkedHashMap<Key, Int>) {
    for (k in m.keys) println(k.s)
}

fun keysMap(m: Map<Key, Int>) {
    for (k in m.keys) println(k.s)
}

fun valuesOf(m: Map<String, Num>) {
    for (v in m.values) println(v.n)
}

fun valuesHash(m: HashMap<String, Num>) {
    for (v in m.values) println(v.n)
}

fun destr(m: Map<Key, Big>) {
    for ((k, v) in m) println(k.s + v.n)
}

fun listOfKeys(l: List<Key>) {
    for (x in l) println(x.s)
}

fun setOfNums(s: Set<Num>) {
    for (x in s) println(x.n)
}

fun arrayListOfBig(l: ArrayList<Big>) {
    for (x in l) println(x.n)
}

fun hashSetOfKeys(s: HashSet<Key>) {
    for (x in s) println(x.s)
}

fun main() {
    val m = LinkedHashMap<Key, Int>()
    m[Key("a")] = 1
    m[Key("b")] = 2
    keysOf(m)
    keysMap(m)
    valuesOf(mapOf("x" to Num(3)))
    valuesHash(hashMapOf("y" to Num(4)))
    val b = LinkedHashMap<Key, Big>()
    b[Key("c")] = Big(5L)
    destr(b)
    listOfKeys(listOf(Key("q")))
    setOfNums(setOf(Num(7)))
    arrayListOfBig(arrayListOf(Big(8L)))
    hashSetOfKeys(hashSetOf(Key("h")))
}
