sealed class Ev {
    class Add(val n: Int) : Ev()
    class Pull : Ev()
}
class Q(val l: ArrayDeque<String>) {
    var n = 0
    fun s(x: String) { n += x.length }
    fun b(e: Ev) {
        when (e) {
            is Ev.Add -> n++
            is Ev.Pull -> l.removeFirstOrNull()?.let { s(it) }
        }
    }
    fun d(e: Ev) {
        when (e) {
            is Ev.Add -> n++
            else -> l.removeFirstOrNull()?.let { s(it) }
        }
    }
}
class W {
    var t = 0
    fun single(k: Int) {
        when (k) {
            1 -> { t = 7 }
        }
    }
    fun loop(k: Int) {
        for (i in 0 until k) {
            when (i) {
                1 -> { t += i }
            }
        }
    }
}
fun k(k: Int): Int {
    var r = 0
    when (k) {
        1 -> { r = 5 }
        2 -> { r = 6 }
    }
    return r
}
fun main() {
    val q = Q(ArrayDeque(listOf("ab", "c")))
    q.b(Ev.Pull()); q.d(Ev.Pull())
    val w = W()
    w.single(1); w.loop(3)
    println(q.n + w.t + k(1) + k(2))
}
