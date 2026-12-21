enum class E(@JvmField var code: Int) {
    A(1), B(2);

    fun bump() {
        code++
        code = code + 2
    }
}

enum class F(@JvmField protected var code: Int, @JvmField internal var tag: String) {
    X(1, "x"), Y(2, "y");

    fun touch(): Int {
        code += 3
        tag = "t"
        return code
    }
}

enum class G(val label: String) {
    P("p"), Q("q");

    @JvmField protected var prot = 1
    @JvmField internal var inter = "i"
    @JvmField protected val pv = 2L
    @JvmField internal val iv: Int? = null

    fun bump2(): Int {
        prot++
        inter = "j"
        return prot + pv.toInt()
    }
}

object O {
    @JvmField var n = 0

    inline fun bump() {
        n++
        --n
        n--
        ++n
    }

    fun use(): Int {
        n += 2
        return n
    }
}

fun main() {
    println(E.A.code)
    E.B.code = 3
    E.A.code++
    E.A.bump()
    println(E.B.code)
    println(F.X.touch())
    F.Y.tag = "z"
    println(F.Y.tag)
    println(G.P.bump2())
    println(G.Q.inter)
    G.P.inter = "k"
    println(G.P.iv)
    println(G.Q.label)
    val o = object {
        @JvmField protected var prot = 1
        @JvmField internal var inter = "i"
        @JvmField protected val pv = 2L
        @JvmField internal val iv: Int? = 4

        fun bump(): Int {
            prot++
            inter = "j"
            return prot + pv.toInt()
        }
    }
    println(o.bump())
    println(o.inter)
    o.inter = "k"
    println(o.iv)
    println(O.use())
}
