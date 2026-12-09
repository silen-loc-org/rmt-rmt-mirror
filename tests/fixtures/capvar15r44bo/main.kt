interface Source {
    fun get(): String
}

fun f(): String {
    var s = "a"
    val o = object : Source {
        override fun get(): String {
            s = s + "b"
            return s
        }
    }
    return o.get()
}

fun main() {
    println(f())
}
