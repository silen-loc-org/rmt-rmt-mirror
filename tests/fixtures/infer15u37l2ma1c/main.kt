class C(val data: MutableMap<String, Any?>)
class D(val xs: MutableList<Any?>)
class E(val xs: List<Any?>)
class Box<T>(val v: T)
class G(val b: Box<Any?>)

fun <T> box(v: T): Box<T> = Box(v)

fun f(m: MutableMap<String, Any?>): Int = m.size
fun fl(xs: MutableList<Any?>): Int = xs.size
fun fs(xs: List<Any?>): Int = xs.size
fun fb(b: Box<Any?>): Any? = b.v
fun gi(b: Box<Int?>): Int = b.v ?: 0
fun ov(m: MutableMap<String, Any?>): Int = m.size + 10
fun ov(xs: MutableList<Any?>): Int = xs.size + 20

fun main() {
    val c = C(mutableMapOf("label" to "a"))
    println(c.data["label"])
    println(f(mutableMapOf("k" to "v")))
    println(fl(mutableListOf("a")))
    println(fs(listOf("a", "b")))
    println(D(mutableListOf("x")).xs)
    println(E(listOf("y")).xs)
    println(fb(box("z")))
    println(G(box("w")).b.v)
    val x: MutableList<Any?> = mutableListOf("a")
    println(x)
    println(C(mutableMapOf("label" to "b")).data)
    println(D(arrayListOf("s")).xs)
    println(C(HashMap()).data)
    println(gi(box(5)))
    println(ov(mutableMapOf("a" to "b")))
    println(ov(mutableListOf("c")))
    val local = mutableMapOf("n" to "m")
    println(local)
    println(C(mutableMapOf()).data)
}
