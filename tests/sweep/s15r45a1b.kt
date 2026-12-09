// Row 15r45a1: reversed indices of an array and a constant first element, run on the JVM.
fun fromArray(a: IntArray): Int {
    var total = 0
    for (i in a.indices.reversed()) total = total * 10 + a[i]
    return total
}

fun fromFirst(k: Int) {
    for (i in (2..k).reversed()) print(i)
    println("")
}

fun main() {
    println(fromArray(intArrayOf(1, 2, 3)))
    fromFirst(5)
    fromFirst(1)
    println(v25())
}

fun v25(): String {
    val s = "Hello"
    var out = ""
    for (i in s.indices.reversed()) out += s[i]
    return out
}
