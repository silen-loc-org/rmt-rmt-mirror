annotation class Mark

@Mark
class Plain

val prop: Array<String> = arrayOf("p", "q")

class Holder(val items: Array<String>) {
    fun copied(): Array<String> {
        val c = items.copyOf()
        return c
    }
}

fun fromParam(d: Array<String>): Int {
    val e = d.copyOf()
    return e.size
}

fun annotations(): Int {
    val a = Plain::class.java.annotations
    val b = a.copyOf()
    return b.size
}

fun main() {
    val d = arrayOf("a", "b")
    val e = d.copyOf()
    println(e.size)
    println(e[1])
    println(fromParam(d))
    val p = prop.copyOf()
    println(p[0])
    println(Holder(d).copied().size)
    println(annotations())
    val n = d.copyOf(3)
    println(n.size)
    val r = d.copyOfRange(0, 1)
    println(r[0])
    val ints = intArrayOf(4, 5, 6)
    val i = ints.copyOf()
    println(i.size)
    val ir = ints.copyOfRange(1, 3)
    println(ir[1])
    val arr = arrayOf<String?>("x", null)
    val f = arr.copyOf()
    println(f.size)
}
