interface Cfg {
    sealed interface Mode {
        data object Imm : Mode
    }
    val mode: Mode get() = Mode.Imm
}

class Outer {
    class Nested(val v: Int)
}

class User {
    fun pick(n: Outer.Nested): Outer.Nested = n
}

fun main() {
    println(Cfg::class.java.name)
    println(User().pick(Outer.Nested(2)).v)
}
