@JvmField internal val tv = 1
@JvmField internal var tw = 2

class C {
    @JvmField internal val iv: Int = 1
    @JvmField protected var pv = 2
    @JvmField protected val p: Int = 1
    @JvmField internal var q = 2
    fun show() = iv + pv + p + q
}

fun main() {
    println(tv + tw)
    println(C().show())
}
