inline fun <T> gi(i: T): T = i

inline fun <T> gs(i: T): String = i.toString() + "!"

inline fun <T> gt(i: T): T {
    val x = i
    return x
}

inline fun <reified T> gr(i: T): T = i

fun main() {
    val a = Array<Int>(3, ::gi)
    println(a.joinToString())
    val b = Array<String>(3, ::gs)
    println(b.joinToString())
    val c = Array<Int>(4, ::gt)
    println(c.joinToString())
    val d = Array<Int>(3, ::gr)
    println(d.joinToString())
}
