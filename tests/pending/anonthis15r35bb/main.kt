interface Named {
    fun name(): String
}

open class Base(val tag: String) {
    val helper = object : Named {
        override fun name(): String = tag + "!"
    }
}

fun main() {
    println(Base("x").helper.name())
}
