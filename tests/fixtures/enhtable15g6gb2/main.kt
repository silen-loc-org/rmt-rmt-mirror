package p
import java.util.HashMap
import java.util.Optional
class E {
 val e = Optional.empty<String>()
 fun g(opt: Optional<String>): String = opt.get()
 fun o(opt: Optional<String>): String = opt.orElse("x")
 fun m(map: HashMap<String, String>, k: String): String = map.getOrDefault(k, "v")
}
