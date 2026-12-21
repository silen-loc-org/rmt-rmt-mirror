fun make(grace: Int): (String?) -> String? = { s ->
    s?.takeIf {
        it.length > grace
    }
}

fun main() {
    println(make(2)("abc"))
}
