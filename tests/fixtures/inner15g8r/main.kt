package demo

class Alpha {
    companion object {
        fun of(s: String): Alpha = Alpha()
    }
}

open class BaseFactory(val parse: (String) -> Alpha)
class ZetaFactory : BaseFactory(Alpha::of)

interface Store {
    fun get(k: String): String = k

    companion object {
        fun empty(): String = ""
    }
}

sealed interface Stop {
    data object Immediate : Stop
    data class Graceful(val ms: Int) : Stop
}

fun main() {
    println(ZetaFactory().parse("x"))
    println(Store.empty())
    println(Stop.Graceful(5).ms)
}
