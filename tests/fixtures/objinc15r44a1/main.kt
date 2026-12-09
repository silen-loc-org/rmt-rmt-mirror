object Counter {
    var n = 0
    fun next() = ++n
    fun back(): Int = n--
    fun dec() { --n }
    fun post(): Int = n++
    fun plus() { n += 2 }
}
object L {
    var big: Long = 5L
    fun a(): Long = big++
    fun b() { big-- }
    fun c(): Long = ++big
}
fun main() {
    println(Counter.next()); println(Counter.back()); Counter.dec(); println(Counter.post()); Counter.plus(); println(Counter.n)
    println(L.a()); L.b(); println(L.c()); other()
}

object Shared {
    var n = 0
    fun next() = ++n
    fun drop() { n-- }
}

object Holder {
    private var p = 1
    fun bump(): Int { p++; return ++p }
}

fun other() {
    println(Shared.next())
    Shared.drop()
    println(Shared.n)
    println(Holder.bump())
}
