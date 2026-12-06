package p

open class Base(private val g: (String) -> String)

class Holder {
    fun make(name: String): Base {
        val k = name.length
        return object : Base({ it + name + k }) {
            override fun toString(): String = name
        }
    }
}
