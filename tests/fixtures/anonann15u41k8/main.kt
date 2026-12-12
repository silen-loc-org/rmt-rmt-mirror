interface Box { fun get(): String }
class Holder {
    private var priv: String = ""
    var pub: String = ""
    fun setPriv2(s: String) { priv = s }
}
fun make(): Any = object : Box {
    var v: String = "a"
    val w: String = "b"
    override fun get(): String = v + w
    fun setIt(s: String) { v = s }
    fun echo(s: String): String = s
    fun nul(s: String?): String? = s
}
fun make2(): Any {
    class Loc(var x: String) {
        fun f(s: String): String = s
    }
    return Loc("q")
}
private class PrivC(var y: String) {
    fun g(s: String): String = s
}
fun useAll() { make(); make2(); PrivC("z") }
fun main() { useAll() }
