class C { @JvmField var x: Int? = null }

object O { @JvmField var y: Long? = null }

enum class E { A; @JvmField var tag: Int? = null }

fun main() {
    val c = C()
    c.x = 5
    println(c.x)
    O.y = 7L
    println(O.y)
    E.A.tag = 3
    println(E.A.tag)
}
