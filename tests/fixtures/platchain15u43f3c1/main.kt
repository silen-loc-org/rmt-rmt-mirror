class T(val n: Int)

fun a1(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.sortedWith(compareBy<T> { it.n })) s += x.n
    return s
}
fun a2(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.toList()) s += x.n
    return s
}
fun a3(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.drop(1)) s += x.n
    return s
}
fun a4(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.reversed()) s += x.n
    return s
}
fun a5(l: ArrayList<T>): Int {
    var s = 0
    for (x in l.sortedWith(compareBy<T> { it.n })) s += x.n
    return s
}
fun a6(l: List<T>): Int {
    var s = 0
    for (x in l.sortedWith(compareBy<T> { it.n })) s += x.n
    return s
}
fun a7(m: Map<String, T>): Int {
    var s = 0
    for (x in m.values.sortedWith(compareBy<T> { it.n })) s += x.n
    return s
}
fun a8(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.sortedWith(compareBy<T> { it.n }).drop(0)) s += x.n
    return s
}
fun b1(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.take(1)) s += x.n
    return s
}
fun b3(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.distinct()) s += x.n
    return s
}
fun b6(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.sortedWith(compareBy<T> { it.n }).reversed()) s += x.n
    return s
}
fun b7(m: LinkedHashMap<String, T>): Int {
    var s = 0
    for (x in m.values.toList().toList()) s += x.n
    return s
}
fun main() {
    val m = LinkedHashMap<String, T>()
    m["a"] = T(3)
    m["b"] = T(1)
    println(a1(m) + a2(m) + a3(m) + a4(m) + a5(ArrayList()) + a6(listOf()) + a7(mapOf()) + a8(m))
    println(b1(m) + b3(m) + b6(m) + b7(m))
}
