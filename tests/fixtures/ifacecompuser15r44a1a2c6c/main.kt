class Named {
    operator fun getValue(thisRef: Any?, property: Any?): String = "named"
    operator fun setValue(thisRef: Any?, property: Any?, value: String) {
        println("set " + value)
    }
}

interface I {
    companion object {
        val q: String by Named()
        var r: String by Named()
    }
}

fun main() {
    println(I.q)
    I.r = "x"
    println(I.r)
}
