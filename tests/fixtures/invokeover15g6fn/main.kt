package p

open class Lens<in IN : Any, out OUT>(private val g: (IN) -> OUT) : (IN) -> OUT {
    override fun invoke(target: IN): OUT = g(target)
}

open class PathLens<out FINAL>(private val get: (String) -> FINAL) : Lens<Int, FINAL>({ _ -> get("x") }) {
    operator fun invoke(target: String): FINAL = get(target)
}

class Same(private val f: (Int) -> String) : Lens<Int, String>(f)
