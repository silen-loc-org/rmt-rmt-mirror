class Box(val first: (String) -> Int, val second: (Int) -> String)

class Mapping {
    companion object {
        inline operator fun invoke(noinline a: (String) -> Int, noinline b: (Int) -> String) = Box(a, b)
    }
}

fun mk() = Mapping({ s: String -> s.length }, { n: Int -> n.toString() })

fun main() {
    println(mk().first("abc"))
}
