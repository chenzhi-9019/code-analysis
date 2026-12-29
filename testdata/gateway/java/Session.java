import java.util.regex.Pattern;

final class Session {
    private Traffic current;
    private Traffic saved;
    private static final Pattern CHANGE = Pattern.compile("=[B0-9][FX0-9]");
    private static final Pattern REQUEST = Pattern.compile("[A-Z]?[0-9]{2}");

    Session(String ports, char reserve) {
        current = new Traffic(ports, reserve);
    }

    char apply(String event) {
        switch (event) {
            case "[":
                if (saved != null) return 'E';
                saved = new Traffic(current);
                break;
            case "]":
            case "~":
                if (saved == null) return 'E';
                if (event.equals("~")) current = saved;
                saved = null;
                break;
            case "N":
                current.reset();
                break;
            default:
                if (REQUEST.matcher(event).matches()) {
                    Character key = event.length() == 3 ? event.charAt(0) : null;
                    return current.route(key, event.substring(event.length() - 2));
                }
                if (!CHANGE.matcher(event).matches()) return 'E';
                current.replace(event.charAt(1), event.charAt(2));
        }
        return 'K';
    }
}
