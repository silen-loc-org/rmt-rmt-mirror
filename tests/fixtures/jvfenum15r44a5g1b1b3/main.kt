enum class G(val label: String) {
    P("p"), Q("q");

    @JvmField protected var prot = 1
    @JvmField internal var inter = "i"
    @JvmField protected val pv = 2L
    @JvmField internal val iv: Int? = null

    fun bump(): Int {
        prot++
        inter = "j"
        return prot + pv.toInt()
    }
}

fun main() {
    println(G.P.bump())
    println(G.Q.inter)
    G.P.inter = "k"
    println(G.P.iv)
    println(G.Q.label)
}
