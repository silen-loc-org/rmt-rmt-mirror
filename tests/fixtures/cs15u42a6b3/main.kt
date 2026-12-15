class CS(val s: String) : CharSequence {
    override val length get() = s.length
    override fun get(index: Int) = s[index]
    override fun subSequence(a: Int, b: Int) = s.subSequence(a, b)
}

abstract class A : CharSequence

class B(val s: String) : A() {
    override val length get() = s.length
    override fun get(index: Int) = s[index]
    override fun subSequence(a: Int, b: Int) = s.subSequence(a, b)
}

fun main() {
    val cs = CS("hello")
    println(cs.length)
    println(cs[1])
    println(cs.subSequence(1, 3))
    println(StringBuilder().append(cs as CharSequence).toString())
    println(B("xyz").length)
}
