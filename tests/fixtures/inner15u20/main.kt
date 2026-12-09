class Outer(val a: Int) {
    inner class In {
        fun get() = this@Outer.a + 1
    }
    fun make(): In = In()
    fun viaThis(): In = this.In()
}

fun main() {
    println(Outer(4).In().get())
    println(Outer(7).make().get())
    println(Outer(9).viaThis().get())
}
