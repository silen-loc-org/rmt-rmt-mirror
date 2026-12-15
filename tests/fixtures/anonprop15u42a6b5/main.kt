val o = object : ArrayList<String>() {}
val r = object : Runnable { override fun run() { println("r") } }
class C {
    val m = object : Runnable { override fun run() { println("m") } }
}
object Holder {
    val h = object : Runnable { override fun run() { println("h") } }
}
fun main() {
    println(o.size)
    r.run()
    C().m.run()
    Holder.h.run()
}
