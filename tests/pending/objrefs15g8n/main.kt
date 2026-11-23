class CT(val s: String) {
    fun header(): String = s
}

object Header {
    val CT_HEADER = { c: CT -> c.header() }
    val REF = CT::header
}

class Comp {
    companion object {
        val REF2 = CT::header
    }
}

fun main() {
    println(Header.CT_HEADER(CT("a")))
    println(Header.REF(CT("b")))
    println(Comp.REF2(CT("c")))
}
