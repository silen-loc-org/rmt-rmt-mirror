data class D(@JvmField val a: Int, @JvmField var b: String = "x")

class K(n: Int) {
    @JvmField var total: Int
    init {
        total = n * 2
    }
    constructor() : this(5)
}

fun local() {
    class L(@JvmField val v: Int) {
        @JvmField var w = 2
    }
    val l = L(4)
    l.w = 5
    println(l.v + l.w)
}

fun main() {
    val d = D(1)
    d.b = "y"
    println(d)
    println(d.copy(a = 2).a)
    val k = K(3)
    k.total += 1
    println(k.total)
    println(K().total)
    local()
}
