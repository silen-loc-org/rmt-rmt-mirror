class C { @JvmField var x: Int? = null }

class D { @JvmField val y: String = "a" }

class F { @JvmField var z: Long? = null }

class V { @JvmField val v: Int? = 9 }

class K { companion object { @JvmField var k: Int? = null } }

object O { @JvmField var y: Long? = null }

enum class E { A; @JvmField var tag: Int? = null }

enum class G(@JvmField val code: Int?) { A(1) }

enum class H { A; var tag: Int? = null }

@JvmField var t: Int? = null

fun main() {
    val c = C()
    c.x = 5
    println(c.x)
    val f = F()
    f.z = 4L
    println(f.z)
    O.y = 7L
    println(O.y)
    E.A.tag = 3
    println(E.A.tag)
    H.A.tag = 6
    println(H.A.tag)
    println(G.A.code)
    println(V().v)
    println(D().y)
    K.k = 2
    println(K.k)
    val o = object { @JvmField var q: Int? = null }
    o.q = 4
    println(o.q)
    t = 3
    println(t)
}
