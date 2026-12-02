fun MutableList<String>.add2(s: String?, v: String) { if (s != null) add(v) }

fun attributes2(a: String?): String = mutableListOf<String>().apply {
    add2(a, "A=$a")
}.toString()

fun f2(s: String?) { if (s != null) println(s) }
fun f7(s: String?, l: MutableList<String>) { if (s != null) l.add(s) }
fun f8(s: String?, l: MutableList<String>) {
    if (s != null) l.add(s)
}
fun f9(s: String?, l: MutableList<String>) { if (s != null) { l.add(s) } }

fun main() {
    println(attributes2("x"))
    f2("y")
    val l = mutableListOf<String>()
    f7("a", l)
    f8("b", l)
    f9("c", l)
    println(l)
}
