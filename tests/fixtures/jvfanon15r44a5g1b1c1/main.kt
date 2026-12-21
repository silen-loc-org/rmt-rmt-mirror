fun main() {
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
}
