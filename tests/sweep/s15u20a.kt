class Outer(var a: Int) {
    inner class In(val b: Int) {
        val z = 5
        var w = 1
        fun get() = a + b + z + w
        fun bump() { w = w + 1; a = a + 1 }
        fun twice(): Int = get() * 2
    }
    fun make(): In = In(2)
}
fun main() {
    val o = Outer(4)
    val i = o.make()
    i.bump()
    println(i.get())
    println(i.twice())
    println(Outer(7).In(1).get())
}
