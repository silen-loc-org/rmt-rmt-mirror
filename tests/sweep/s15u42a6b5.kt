val o = object : ArrayList<String>() {}
val r = object : Runnable { override fun run() { println("r") } }
class C {
    val m = object : Runnable { override fun run() { println("m") } }
    companion object {
        val k = object : Runnable { override fun run() { println("k") } }
    }
}
object Holder {
    val h = object : Runnable { override fun run() { println("h") } }
}
fun main() {
    o.add("x")
    println(o.size)
    r.run()
    C().m.run()
    C.k.run()
    Holder.h.run()
}
