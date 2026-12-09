class Outer(val a: Int) {
    private val secret = 10
    fun twice(): Int = a * 2
    inner class In(val b: Int) {
        fun get() = a + b
        fun outerCall() = twice() + 1
        fun sec() = secret
        fun self(): Int = this@In.b
        fun lam(): Int { val f = { a + 1 }; return f() }
        fun str(): String = "a=$a"
    }
    fun make(): In = In(3)
    fun other(): In = this.In(5)
}
fun main() {
    val i = Outer(4).make()
    println(i.get())
    println(i.outerCall())
    println(i.sec())
    println(i.self())
    println(i.lam())
    println(i.str())
    println(Outer(6).other().get())
}
