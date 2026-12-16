class Obj {
    fun show(s: String) {
        println(s)
    }
}

inline fun Obj.tap(block: (Obj) -> Unit): Obj {
    block(this)
    return this
}

fun run(x: Obj) {
    x.tap { it.show("a") }
}

fun main() {
    run(Obj())
}
