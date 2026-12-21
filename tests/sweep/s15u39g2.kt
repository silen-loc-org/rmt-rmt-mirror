fun <T> id(x: T): T = x

fun b1(l: java.util.ArrayList<Int>): Any {
    val a: Any = l.get(0)
    return a
}

fun b2(l: java.util.ArrayList<Int>): Any {
    val a: Any = id(l.get(0))
    return a
}

fun b3(l: java.util.ArrayList<Int>): Any? {
    val a: Any? = l.get(0)
    return a
}

fun b4(l: java.util.ArrayList<Int>) {
    val a: Any = l.get(0)
    println(a)
}

fun main() {
    val l = java.util.ArrayList<Int>()
    l.add(7)
    println(b1(l))
    println(b2(l))
    println(b3(l))
    b4(l)
    val a: Any = l.get(0)
    println(a)
}
