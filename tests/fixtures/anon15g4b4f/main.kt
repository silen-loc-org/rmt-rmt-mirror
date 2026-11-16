interface Named {
    fun name(): String
}

fun makeNamed(): Named = object : Named {
    override fun name(): String = "anon"
}

fun main() {
    println(makeNamed().name())
}
