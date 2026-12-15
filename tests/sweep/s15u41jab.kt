sealed class Ev {
    class Add(val n: Int) : Ev()
    class Pull : Ev()
}
class Q(val l: ArrayDeque<String>) {
    var n = 0
    fun s(x: String) { n += x.length }
    fun run(e: Ev) {
        when (e) {
            is Ev.Add -> {
                n++
                l.removeFirstOrNull()?.let { s(it) }
            }
            is Ev.Pull -> {
                l.removeFirstOrNull()?.let { s(it) }
            }
        }
    }
    fun withElse(e: Ev) {
        when (e) {
            is Ev.Pull -> {
                l.removeFirstOrNull()?.let { s(it) }
            }
            else -> n++
        }
    }
    fun loop(e: Ev) {
        when (e) {
            is Ev.Add -> {
                n++
                l.removeFirstOrNull()?.let { s(it) }
            }
            is Ev.Pull -> n--
        }
        n++
    }
}
fun main() {
    val q = Q(ArrayDeque(listOf("ab", "c", "def")))
    q.run(Ev.Pull())
    q.run(Ev.Add(1))
    q.withElse(Ev.Pull())
    q.withElse(Ev.Add(2))
    q.loop(Ev.Pull())
    q.loop(Ev.Add(3))
    println("n=${q.n} left=${q.l.size}")
}
